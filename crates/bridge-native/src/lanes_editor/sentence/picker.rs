//! The files picker, and the file chips it fills: a rule's "it changes" condition and a review tool's Files narrowing both
//! hold a list of lines read as a `.gitignore` reads them. Pressing "+ Files" opens the picker straight under the button,
//! as wide as the sentence from the button's left edge: a search box, the repository's files and folders fuzzy-matched
//! with the letters that matched lit, and under them "Every file like it" for the one highlighted and "Write a pattern".
//!
//! Keys: ↑ and ↓ move through the rows, Enter adds the line, ⌥Enter adds it as an exception (`!path`), Esc shuts the picker
//! and the keys go back to "+ Files". The picker stays open after an add, so several lines go in one visit.

use std::time::Duration;

use core_model::rule::Patterns;
use gpui::{anchored, deferred, div, point, prelude::*, px, svg, Anchor, AnyElement, Context, Entity, FontWeight, HighlightStyle, Keystroke, MouseButton, Pixels, Role, SharedString, StyledText, Subscription, Task, Window};
use gpui_component::input::{Input, InputEvent, InputState};
use ipc::{FilesFound, RuleAct, RuleCondition};

use super::{name_of, Sentence, Slot};
use crate::assets::icon_path;
use crate::labels::labelled;
use crate::lanes_editor::rule::{self, FileKind};
use crate::lanes_editor::LanesEditor;
use crate::look::{token, Look};
use crate::settings::view::{bounds_of, mono, ringed, tip};

/// The results the picker lists.
pub const SHOWN: usize = 8;
/// The files "Would match" lists.
pub const WOULD_SHOWN: usize = 6;

/// One result: a path, whether it is a folder, and the bytes of it the typed letters matched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub path: String,
    pub folder: bool,
    pub lit: Vec<usize>,
}

/// The files and folders `found` holds whose paths hold the letters of `query` in order, best first, the shorter path before
/// the longer of an equal match. Nothing typed lists none, so the picker stays a box and leaves the sentence under it in view.
pub fn hits(query: &str, found: &FilesFound) -> Vec<Hit> {
    let typed = query.trim().to_lowercase();
    if typed.is_empty() {
        return Vec::new();
    }
    let mut ranked: Vec<(u32, Hit)> = Vec::new();
    for (paths, folder) in [(&found.folders, true), (&found.paths, false)] {
        for path in paths {
            let lowered = path.to_lowercase();
            let Some((score, lit)) = crate::new_project::fuzzy(&typed, &lowered) else { continue };
            // Bytes of the lower-cased path stand for bytes of the path only where lower-casing kept its length.
            let lit = if lowered.len() == path.len() { lit } else { Vec::new() };
            ranked.push((score, Hit { path: path.clone(), folder, lit }));
        }
    }
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.path.len().cmp(&b.1.path.len())).then(a.1.path.cmp(&b.1.path)));
    ranked.into_iter().take(SHOWN).map(|(_, hit)| hit).collect()
}

/// The line a result adds: a folder as `path/`, a file as `path`, and an exception with `!` before it.
pub fn line_of(path: &str, folder: bool, except: bool) -> String {
    let body = if folder && !path.ends_with('/') { format!("{path}/") } else { path.to_string() };
    if except {
        format!("!{body}")
    } else {
        body
    }
}

/// `*.<ext>` for a file with an extension.
pub fn extension_line(path: &str) -> Option<String> {
    let name = path.rsplit('/').next()?;
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty() && !ext.is_empty()).then(|| format!("*.{ext}"))
}

/// Every file `found` holds, as one list.
pub fn files_of(found: &FilesFound) -> Vec<String> {
    found.paths.clone()
}

/// The files `lines` pick, each with whether the lines as a whole still pick it: a file a line excepts is listed, with
/// `false`, so it can be drawn struck through. Nothing is listed for no lines.
pub fn would_match(lines: &[String], files: &[String]) -> Vec<(String, bool)> {
    if lines.is_empty() {
        return Vec::new();
    }
    let whole = Patterns::new(lines);
    let wanted = Patterns::new(lines.iter().filter(|line| !line.starts_with('!')));
    let mut picked: Vec<&String> = files.iter().filter(|path| wanted.selects(path)).collect();
    picked.sort();
    picked.into_iter().take(WOULD_SHOWN).map(|path| (path.clone(), whole.selects(path))).collect()
}

/// What a picker adds lines to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    /// The files of the `at`th condition of the sentence.
    If(usize),
    /// The files one review tool of an act narrows to, by the Do and the tool.
    Tool(usize, usize),
}

impl Target {
    /// The press that opened it, which has the keys back when it shuts.
    pub(super) fn opener(self) -> Slot {
        match self {
            Target::If(at) => Slot::AddFiles(at),
            Target::Tool(at, tool) => Slot::AddNarrow(at, tool),
        }
    }
}

/// What the picker lists: a result, the line for every file like the highlighted one, and Write a pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Hit(usize),
    Extension,
    Pattern,
}

pub(super) struct Picker {
    pub(super) target: Target,
    pub(super) input: Entity<InputState>,
    query: String,
    /// What Fleet last said of the repository's files, narrowed to `query`.
    found: FilesFound,
    /// The row highlighted, among `rows`.
    at: usize,
    /// The result the extension line is for: the last one the highlight stood on.
    anchor: usize,
    /// The box is a line written as typed, not a search.
    free: bool,
    _lookup: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl Picker {
    fn hits(&self) -> Vec<Hit> {
        hits(&self.query, &self.found)
    }

    fn extension(&self, hits: &[Hit]) -> Option<String> {
        let hit = hits.get(self.anchor)?;
        if hit.folder {
            return None;
        }
        extension_line(&hit.path)
    }

    fn rows(&self) -> Vec<Row> {
        let hits = self.hits();
        let mut rows: Vec<Row> = (0..hits.len()).map(Row::Hit).collect();
        if self.extension(&hits).is_some() {
            rows.push(Row::Extension);
        }
        rows.push(Row::Pattern);
        rows
    }

    fn step(&mut self, down: bool) {
        let rows = self.rows();
        let count = rows.len().max(1);
        self.at = if down { (self.at + 1) % count } else { (self.at + count - 1) % count };
        if let Some(Row::Hit(at)) = rows.get(self.at) {
            self.anchor = *at;
        }
    }
}

impl LanesEditor {
    /// Open the picker for `target`, under the press that stands for it. The keys go into its box.
    pub(super) fn open_picker(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.repo_files.clone();
        let Some(sentence) = self.sentence.as_mut() else { return };
        sentence.menu = None;
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Search files and folders"));
        let typed = cx.subscribe_in(&input, window, |this, input, event: &InputEvent, window, cx| match event {
            InputEvent::Change => {
                let said = input.read(cx).value().to_string();
                this.picker_typed(said, window, cx);
            }
            InputEvent::Blur if !this.typing(window, cx) => this.close_picker(false, window, cx),
            _ => {}
        });
        sentence.picker = Some(Picker { target, input: input.clone(), query: String::new(), found, at: 0, anchor: 0, free: false, _lookup: None, _subs: vec![typed] });
        input.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    /// Shut the picker. With `restore` the keys go back to the press that opened it.
    pub(super) fn close_picker(&mut self, restore: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sentence) = self.sentence.as_mut() else { return };
        let Some(picker) = sentence.picker.take() else { return };
        if restore {
            window.focus(sentence.handle(picker.target.opener()), cx);
        }
        cx.notify();
    }

    /// Whether the keys are in the picker's box.
    pub(super) fn picker_typing(&self, window: &Window, cx: &gpui::App) -> bool {
        self.sentence.as_ref().and_then(|sentence| sentence.picker.as_ref()).is_some_and(|picker| gpui::Focusable::focus_handle(picker.input.read(cx), cx).is_focused(window))
    }

    /// The box changed: the highlight goes to the first row, and Fleet is asked once typing has paused.
    fn picker_typed(&mut self, said: String, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(picker) = self.sentence.as_mut().and_then(|sentence| sentence.picker.as_mut()) else { return };
        if picker.free {
            picker.query = said;
            return;
        }
        picker.query = said.clone();
        picker.at = 0;
        picker.anchor = 0;
        let (wire, repository) = (self.wire.clone(), self.subject.repository.clone());
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(150)).await;
            let ask = cx.update(|app| wire.files(&repository, &said, app));
            let Ok(found) = ask.await else { return };
            let _ = this.update(cx, |this, cx| {
                for path in &found.paths {
                    if !this.repo_files.paths.contains(path) {
                        this.repo_files.paths.push(path.clone());
                    }
                }
                for folder in &found.folders {
                    if !this.repo_files.folders.contains(folder) {
                        this.repo_files.folders.push(folder.clone());
                    }
                }
                if let Some(picker) = this.sentence.as_mut().and_then(|sentence| sentence.picker.as_mut()) {
                    if picker.query == said {
                        picker.found = found;
                    }
                }
                cx.notify();
            });
        });
        if let Some(picker) = self.sentence.as_mut().and_then(|sentence| sentence.picker.as_mut()) {
            picker._lookup = Some(task);
        }
        cx.notify();
    }

    /// The picker's keys while its box holds them. `true` where one was taken.
    pub(super) fn picker_key(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let mods = &key.modifiers;
        if mods.platform || mods.control {
            return false;
        }
        let Some(free) = self.sentence.as_ref().and_then(|sentence| sentence.picker.as_ref()).map(|picker| picker.free) else { return false };
        match key.key.as_str() {
            "escape" => self.close_picker(true, window, cx),
            "tab" => {}
            "up" | "down" if !free => {
                if let Some(picker) = self.sentence.as_mut().and_then(|sentence| sentence.picker.as_mut()) {
                    picker.step(key.key == "down");
                }
                crate::ui_sounds::moved();
                cx.notify();
            }
            "enter" => self.picker_enter(mods.alt, window, cx),
            _ => return false,
        }
        true
    }

    /// Enter on the row highlighted, or its exception form with ⌥.
    fn picker_enter(&mut self, except: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picker) = self.sentence.as_mut().and_then(|sentence| sentence.picker.as_mut()) else { return };
        if picker.free {
            let typed = picker.input.read(cx).value().trim().to_string();
            if typed.is_empty() {
                return;
            }
            let line = if except && !typed.starts_with('!') { format!("!{typed}") } else { typed };
            return self.picker_add(line, window, cx);
        }
        let hits = picker.hits();
        let rows = picker.rows();
        let line = match rows.get(picker.at).copied() {
            Some(Row::Hit(at)) => hits.get(at).map(|hit| line_of(&hit.path, hit.folder, except)),
            Some(Row::Extension) => picker.extension(&hits).map(|line| if except { format!("!{line}") } else { line }),
            Some(Row::Pattern) => {
                picker.free = true;
                picker.query.clear();
                picker.input.update(cx, |state, cx| {
                    state.set_value("", window, cx);
                    state.set_placeholder("A line, as a .gitignore reads it", window, cx);
                });
                cx.notify();
                return;
            }
            None => None,
        };
        if let Some(line) = line {
            self.picker_add(line, window, cx);
        }
    }

    /// Add `line` to what the picker is for: one edit of the rule, which stays open for the next.
    pub(super) fn picker_add(&mut self, line: String, window: &mut Window, cx: &mut Context<Self>) {
        let vocab = self.vocab();
        let Some(sentence) = self.sentence.as_mut() else { return };
        let Some(target) = sentence.picker.as_ref().map(|picker| picker.target) else { return };
        let name = if sentence.base.name.is_empty() { "the rule".to_string() } else { sentence.base.name.clone() };
        let said = match target {
            Target::If(at) => match sentence.ifs.get_mut(at) {
                Some(Some(RuleCondition::ChangesFiles { files })) => {
                    let added = rule::with_line(files, &line);
                    if added == *files {
                        return;
                    }
                    *files = added;
                    format!("Added {line} to the files {name} looks at")
                }
                _ => return,
            },
            Target::Tool(at, tool) => {
                let mut picks = sentence.picks(at).to_vec();
                let Some(pick) = picks.get_mut(tool) else { return };
                let added = rule::with_line(&pick.only.paths, &line);
                if added == pick.only.paths {
                    return;
                }
                pick.only.paths = added;
                sentence.dos[at] = Some(RuleAct::RunReviewTools { tools: picks, cap_cents: sentence.cap(at) });
                format!("Added {line} to the files a review tool of {name} looks at")
            }
        };
        sentence.sync(&vocab, cx);
        if let Some(picker) = sentence.picker.as_mut() {
            picker.at = 0;
            picker.anchor = 0;
            picker.query.clear();
            picker.free = false;
            picker.input.update(cx, |state, cx| {
                state.set_value("", window, cx);
                state.set_placeholder("Search files and folders", window, cx);
            });
        }
        self.land(said, window, cx);
        cx.notify();
    }

    /// A file chip taken out of its condition.
    pub(super) fn remove_file(&mut self, slot: Slot, window: &mut Window, cx: &mut Context<Self>) {
        let vocab = self.vocab();
        let Slot::File(at, n) = slot else { return };
        let Some(sentence) = self.sentence.as_mut() else { return };
        let name = if sentence.base.name.is_empty() { "the rule".to_string() } else { sentence.base.name.clone() };
        let Some(Some(RuleCondition::ChangesFiles { files })) = sentence.ifs.get_mut(at) else { return };
        let Some(line) = files.get(n).cloned() else { return };
        *files = rule::without_line(files, n);
        let said = format!("Took {line} out of the files {name} looks at");
        sentence.sync(&vocab, cx);
        window.focus(sentence.handle(Slot::AddFiles(at)), cx);
        self.land(said, window, cx);
        cx.notify();
    }

    // ---- drawn ----------------------------------------------------------------------------------

    /// One chip of a file list: a folder, a file or an exception, with a ✕ that takes it out.
    fn file_chip(&self, look: &Look, slot: Slot, line: &str, window: &Window, cx: &Context<Self>) -> AnyElement {
        let Some(sentence) = &self.sentence else { return div().into_any_element() };
        let (kind, said) = rule::file_chip(line);
        let red = look.color(token::STATUS_COMPLETED_FAILED);
        let chip = div()
            .id(SharedString::from(format!("rule-chip:{}", name_of(slot))))
            .min_w_0()
            .max_w_full()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .h(look.length(token::H_CONTROL_SM))
            .px(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(if kind == FileKind::Except { red.opacity(0.5) } else { look.color(token::BORDER_STRONG) })
            .bg(if kind == FileKind::Except { look.color(token::STATUS_COMPLETED_FAILED_BG) } else { look.color(token::BG_SUNKEN) })
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .text_color(if kind == FileKind::Except { red } else { look.color(token::FG_DEFAULT) })
            .children(match kind {
                FileKind::Folder => Some(svg().flex_none().path(icon_path("folder")).size(look.length(token::SPACE_4)).text_color(look.color(token::ACCENT))),
                FileKind::File => Some(svg().flex_none().path(icon_path("file")).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_MUTED))),
                FileKind::Except => None,
            })
            .child(div().min_w_0().truncate().child(SharedString::from(said.clone())))
            .child(svg().flex_none().path(icon_path("x")).size(look.length(token::SPACE_4)).text_color(if kind == FileKind::Except { red } else { look.color(token::FG_SUBTLE) }));
        let handle = sentence.handle(slot).clone();
        let chip = ringed(look, chip.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))), &handle, window)
            .track_focus(&handle)
            .tooltip(tip(format!("Take out {said}")))
            .on_click(cx.listener(move |this, _, window, cx| this.remove_file(slot, window, cx)));
        labelled(chip, Role::Button, format!("Remove {said}")).into_any_element()
    }

    /// The button that opens a picker: a chip's height, a dashed outline, a plus and "Files".
    pub(super) fn files_button(&self, look: &Look, slot: Slot, target: Target, window: &Window, cx: &Context<Self>) -> AnyElement {
        let Some(sentence) = &self.sentence else { return div().into_any_element() };
        let open = sentence.picker.as_ref().is_some_and(|picker| picker.target == target);
        let button = div()
            .id(SharedString::from(format!("rule-add:{}", name_of(slot))))
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .h(look.length(token::H_CONTROL_SM))
            .px(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_dashed()
            .border_color(look.color(if open { token::ACCENT } else { token::BORDER_STRONG }))
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .text_color(look.color(token::FG_MUTED))
            .whitespace_nowrap()
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .child(svg().flex_none().path(icon_path("plus")).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_MUTED)))
            .child("Files");
        let handle = sentence.handle(slot).clone();
        let button = ringed(look, button, &handle, window).track_focus(&handle).on_click(cx.listener(move |this, _, window, cx| {
            if this.sentence.as_ref().and_then(|sentence| sentence.picker.as_ref()).is_some_and(|picker| picker.target == target) {
                this.close_picker(true, window, cx);
            } else {
                this.open_picker(target, window, cx);
            }
        }));
        labelled(button, Role::ComboBox, sentence.name(slot, &self.vocab())).into_any_element()
    }

    /// A condition on files, drawn as its own block of the sentence, flush with the sentence's left edge: "if" and the field that
    /// says "it changes", under them the chips of its lines, and under the chips "+ Files", which opens the picker at its own
    /// left edge as wide as the sentence.
    pub(super) fn files_condition(&self, look: &Look, sentence: &Sentence, at: usize, field: AnyElement, window: &Window, cx: &Context<Self>) -> AnyElement {
        let lines: Vec<String> = match sentence.ifs.get(at) {
            Some(Some(RuleCondition::ChangesFiles { files })) => files.clone(),
            _ => Vec::new(),
        };
        let word = if at == 0 { "if" } else { "and" };
        let chips: Vec<AnyElement> = lines.iter().enumerate().map(|(n, line)| self.file_chip(look, Slot::File(at, n), line, window, cx)).collect();
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_start()
            .gap(look.length(token::SPACE_2))
            .child(div().flex().items_center().gap(look.length(token::SPACE_2)).child(self.word(look, word)).child(field))
            .children((!chips.is_empty()).then(|| div().w_full().min_w_0().flex().flex_wrap().items_center().gap(look.length(token::SPACE_2)).children(chips)))
            .child(self.files_button(look, Slot::AddFiles(at), Target::If(at), window, cx))
            .into_any_element()
    }

    /// The lines whose files "Would match" lists: the first condition on files that holds a line, else the files of the tool the
    /// picker is open for.
    fn would_lines(&self, sentence: &Sentence) -> Vec<String> {
        if let Some(Target::Tool(at, tool)) = sentence.picker.as_ref().map(|picker| picker.target) {
            return sentence.picks(at).get(tool).map(|pick| pick.only.paths.clone()).unwrap_or_default();
        }
        sentence.ifs.iter().flatten().filter_map(rule::files_of).find(|files| !files.is_empty()).map(<[String]>::to_vec).unwrap_or_default()
    }

    /// The rows "Would match" takes, header included, for the panel's height.
    pub(super) fn would_rows(&self, sentence: &Sentence) -> usize {
        let lines = self.would_lines(sentence);
        if lines.is_empty() {
            return 0;
        }
        1 + would_match(&lines, &files_of(&self.repo_files)).len().max(1)
    }

    /// "Would match in <repository>" and the files the lines pick, with the ones an exception takes out struck through.
    pub(super) fn would_match_block(&self, look: &Look, sentence: &Sentence) -> Option<AnyElement> {
        let lines = self.would_lines(sentence);
        if lines.is_empty() {
            return None;
        }
        let picked = would_match(&lines, &files_of(&self.repo_files));
        let title = format!("Would match in {}", self.subject.repository);
        let heading = div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_MUTED)).child(SharedString::from(title.clone()));
        let rows: Vec<AnyElement> = if picked.is_empty() {
            vec![div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_SUBTLE)).child("No file").into_any_element()]
        } else {
            picked
                .into_iter()
                .map(|(path, kept)| {
                    let row = div()
                        .id(SharedString::from(format!("rule-would:{path}")))
                        .font_family(mono(look))
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .text_color(look.color(if kept { token::FG_DEFAULT } else { token::FG_SUBTLE }))
                        .when(!kept, |row| row.line_through())
                        .child(SharedString::from(path.clone()));
                    labelled(row, Role::ListItem, if kept { path } else { format!("{path}, excepted") }).into_any_element()
                })
                .collect()
        };
        let list = div().id("rule-would-match").flex().flex_col().children(rows);
        let block = div().id("rule-would-block").flex().flex_col().gap(look.length(token::SPACE_1)).child(heading).child(labelled(list, Role::List, title));
        Some(block.into_any_element())
    }

    /// The picker under its press: where that was drawn last, as wide as the sentence from its left edge, over everything.
    pub(super) fn render_picker(&self, look: &Look, window: &mut Window, cx: &Context<Self>) -> Option<AnyElement> {
        let sentence = self.sentence.as_ref()?;
        let picker = sentence.picker.as_ref()?;
        let vocab = self.vocab();
        let opener = sentence.name(picker.target.opener(), &vocab);
        let group_name = if sentence.base.name.is_empty() { "New rule".to_string() } else { sentence.base.name.clone() };
        let (Some(button), Some(group)) = (bounds_of(window, cx, Role::ComboBox, &opener), bounds_of(window, cx, Role::Group, &group_name)) else {
            // The press is drawn this frame for the first time: the picker follows on the next one.
            window.on_next_frame(|window, _| window.refresh());
            return None;
        };
        let gap = look.length(token::SPACE_1);
        let inner_right = group.right() - look.length(token::SPACE_3) - look.length(token::BORDER_WIDTH);
        let wide = (inner_right - button.left()).max(look.length(token::W_MENU));
        let hits = picker.hits();
        let rows = picker.rows();
        let lit = HighlightStyle { color: Some(look.color(token::ACCENT)), font_weight: Some(FontWeight(look.number(token::WEIGHT_HEADING))), ..HighlightStyle::default() };
        let tall = look.length(token::H_CONTROL);
        let column_add = look.length(token::SPACE_12) + look.length(token::SPACE_2);
        let column_except = look.length(token::SPACE_12) + look.length(token::SPACE_6);
        let button_of = |id: String, said: &'static str, name: String, wide: gpui::Pixels| {
            let button = div()
                .id(SharedString::from(id))
                .flex_none()
                .w(wide)
                .h(look.length(token::H_CONTROL_SM))
                .flex()
                .items_center()
                .justify_center()
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .text_color(look.color(token::FG_DEFAULT))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .child(said);
            (button, name)
        };
        let mut body: Vec<AnyElement> = Vec::new();
        if picker.free {
            body.push(div().px(look.length(token::SPACE_2)).py(look.length(token::SPACE_1)).text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_MUTED)).child("Enter adds the line as typed. A line that starts with ! is an exception.").into_any_element());
        } else {
            for (n, hit) in hits.iter().enumerate() {
                let here = rows.get(picker.at) == Some(&Row::Hit(n));
                let spans: Vec<(std::ops::Range<usize>, HighlightStyle)> = hit.lit.iter().filter_map(|&at| hit.path.get(at..).and_then(|rest| rest.chars().next()).map(|one| (at..at + one.len_utf8(), lit))).collect();
                let (add_line, except_line) = (line_of(&hit.path, hit.folder, false), line_of(&hit.path, hit.folder, true));
                let (add, add_name) = button_of(format!("rule-pick-add:{n}"), "Add", format!("Add {add_line}"), column_add);
                let (except, except_name) = button_of(format!("rule-pick-except:{n}"), "Except", format!("Except {}", hit.path), column_except);
                let add = labelled(add.on_click(cx.listener(move |this, _, window, cx| this.picker_add(add_line.clone(), window, cx))), Role::Button, add_name);
                let except = labelled(except.on_click(cx.listener(move |this, _, window, cx| this.picker_add(except_line.clone(), window, cx))), Role::Button, except_name);
                let row = div()
                    .id(SharedString::from(format!("rule-pick:{n}")))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .h(tall)
                    .px(look.length(token::SPACE_2))
                    .rounded(look.length(token::RADIUS_SM))
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_DEFAULT))
                    .when(here, |row| row.bg(look.color(token::BG_HOVER)))
                    .child(svg().flex_none().path(icon_path(if hit.folder { "folder" } else { "file" })).size(look.length(token::SPACE_4)).text_color(look.color(if hit.folder { token::ACCENT } else { token::FG_MUTED })))
                    .child(div().flex_1().min_w_0().truncate().child(StyledText::new(hit.path.clone()).with_highlights(spans)))
                    .child(add)
                    .child(except);
                body.push(labelled(row, Role::ListItem, hit.path.clone()).into_any_element());
            }
            if hits.is_empty() && !picker.query.trim().is_empty() {
                body.push(div().px(look.length(token::SPACE_2)).h(tall).flex().items_center().text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_SUBTLE)).child("No file or folder").into_any_element());
            }
        }
        let separator = || div().h(look.length(token::BORDER_WIDTH)).my(look.length(token::SPACE_1)).bg(look.color(token::BORDER_SUBTLE)).into_any_element();
        let under = |id: &'static str, here: bool, said: SharedString, name: String, line: Option<String>, glyph: &'static str| {
            let row = div()
                .id(id)
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .h(tall)
                .px(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_SM))
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_DEFAULT))
                .cursor_pointer()
                .when(here, |row| row.bg(look.color(token::BG_HOVER)))
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .child(svg().flex_none().path(icon_path(glyph)).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_MUTED)))
                .child(said);
            (row, name, line)
        };
        if !picker.free {
            body.push(separator());
            if let Some(line) = picker.extension(&hits) {
                let here = rows.get(picker.at) == Some(&Row::Extension);
                let (row, name, line) = under("rule-pick-extension", here, SharedString::from(format!("Every file like it: {line}")), format!("Every file like it: {line}"), Some(line), "files");
                let row = row.on_click(cx.listener(move |this, _, window, cx| {
                    if let Some(line) = line.clone() {
                        this.picker_add(line, window, cx);
                    }
                }));
                body.push(labelled(row, Role::Button, name).into_any_element());
            }
            let here = rows.get(picker.at) == Some(&Row::Pattern);
            let (row, name, _) = under("rule-pick-pattern", here, SharedString::from("Write a pattern"), "Write a pattern".to_string(), None, "pencil-line");
            let row = row.on_click(cx.listener(|this, _, window, cx| {
                if let Some(picker) = this.sentence.as_mut().and_then(|sentence| sentence.picker.as_mut()) {
                    if let Some(at) = picker.rows().iter().position(|row| *row == Row::Pattern) {
                        picker.at = at;
                    }
                }
                this.picker_enter(false, window, cx);
            }));
            body.push(labelled(row, Role::Button, name).into_any_element());
        }
        let search = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .h(tall)
            .px(look.length(token::SPACE_2))
            .child(svg().flex_none().path(icon_path("search")).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_SUBTLE)))
            .child(div().flex_1().min_w_0().child(labelled(div().id("rule-pick-search").key_context(crate::keymap::TEXT_BOX).w_full().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).child(Input::new(&picker.input)), Role::TextInput, if picker.free { "Pattern" } else { "Search files" })));
        let list = div()
            .id("rule-picker")
            .occlude()
            .w(wide)
            .flex()
            .flex_col()
            .p(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_OVERLAY))
            .shadow(look.shadows(token::SHADOW_OVERLAY))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(search)
            .child(separator())
            .children(body);
        // The list always opens straight under the button, never over the sentence. Where the window has no room below, the
        // page scrolls up by the shortfall (at most so far that the button leaves it) and the next frame draws it there.
        let want = tall * (hits.len().max(1) as f32 + 5.);
        let short = want + gap * 2. - (window.viewport_size().height - button.bottom());
        if let (true, Some(page)) = (short > px(0.), self.page.as_ref()) {
            let by = short.min((button.top() - page.bounds().top()).max(px(0.)));
            let offset = page.offset();
            let y = (offset.y - by).max(-page.max_offset().y).min(Pixels::ZERO);
            if y != offset.y {
                page.set_offset(point(offset.x, y));
                window.refresh();
            }
        }
        let (at, corner) = (point(button.left(), button.bottom() + gap), Anchor::TopLeft);
        Some(deferred(anchored().position(at).anchor(corner).snap_to_window_with_margin(gap).child(labelled(list, Role::Menu, "Files"))).with_priority(2).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found() -> FilesFound {
        FilesFound {
            paths: ["db/schema.sql", "db/seeds.sql", "docs/schema-notes.md", "README.md"].map(String::from).to_vec(),
            folders: ["db", "db/migrations", "docs"].map(String::from).to_vec(),
        }
    }

    #[test]
    fn typed_letters_pick_the_paths_that_hold_them_in_order_best_first_with_the_matched_letters_lit() {
        let found = hits("schem", &found());
        let paths: Vec<&str> = found.iter().map(|hit| hit.path.as_str()).collect();
        assert_eq!(paths, ["db/schema.sql", "docs/schema-notes.md"]);
        assert_eq!(found[0].lit.len(), 5);
        assert!(found[0].lit.iter().all(|at| *at >= 3 && *at < 8), "the letters of schem in db/schema.sql: {:?}", found[0].lit);
    }

    #[test]
    fn nothing_typed_lists_nothing_and_a_folder_is_found_by_its_letters_like_a_file() {
        assert!(hits("", &found()).is_empty());
        assert!(hits("   ", &found()).is_empty());
        let migrations = hits("migr", &found());
        assert_eq!(migrations[0].path, "db/migrations");
        assert!(migrations[0].folder);
    }

    #[test]
    fn a_folder_adds_with_a_slash_a_file_as_it_is_and_an_exception_with_a_bang() {
        assert_eq!(line_of("db/migrations", true, false), "db/migrations/");
        assert_eq!(line_of("db/schema.sql", false, false), "db/schema.sql");
        assert_eq!(line_of("db/migrations/README.md", false, true), "!db/migrations/README.md");
        assert_eq!(line_of("db/migrations", true, true), "!db/migrations/");
    }

    #[test]
    fn every_file_like_it_is_the_extension_and_a_file_without_one_has_none() {
        assert_eq!(extension_line("db/schema.sql").as_deref(), Some("*.sql"));
        assert_eq!(extension_line("docs/archive.tar.gz").as_deref(), Some("*.gz"));
        assert_eq!(extension_line("Makefile"), None);
        assert_eq!(extension_line("config/.gitignore"), None);
    }
}
